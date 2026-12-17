//! Minimal OpenRGB SDK client (protocol ≤ 1) for keyboard / device lighting.
use serde::{Deserialize, Serialize};
use std::io::{Read, Write};
use std::net::TcpStream;
use std::time::Duration;

const MAGIC: &[u8; 4] = b"ORGB";
const ID_REQUEST_CONTROLLER_COUNT: u32 = 0;
const ID_REQUEST_CONTROLLER_DATA: u32 = 1;
const ID_REQUEST_PROTOCOL_VERSION: u32 = 40;
const ID_SET_CLIENT_NAME: u32 = 50;
const ID_UPDATELEDS: u32 = 1050;
const ID_SETCUSTOMMODE: u32 = 1100;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OpenRgbStatus {
    pub ok: bool,
    pub message: String,
    pub devices: u32,
}

struct Cursor<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> Cursor<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self { data, pos: 0 }
    }

    fn remaining(&self) -> usize {
        self.data.len().saturating_sub(self.pos)
    }

    fn take(&mut self, n: usize) -> Result<&'a [u8], String> {
        if self.remaining() < n {
            return Err("OpenRGB device data truncated".into());
        }
        let slice = &self.data[self.pos..self.pos + n];
        self.pos += n;
        Ok(slice)
    }

    fn u16(&mut self) -> Result<u16, String> {
        let b = self.take(2)?;
        Ok(u16::from_le_bytes([b[0], b[1]]))
    }

    fn u32(&mut self) -> Result<u32, String> {
        let b = self.take(4)?;
        Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    fn i32(&mut self) -> Result<i32, String> {
        Ok(self.u32()? as i32)
    }

    fn skip_string(&mut self) -> Result<(), String> {
        let len = self.u16()? as usize;
        let _ = self.take(len)?;
        Ok(())
    }

    fn skip_colors(&mut self) -> Result<(), String> {
        let n = self.u16()? as usize;
        let _ = self.take(n * 4)?;
        Ok(())
    }
}

fn send_packet(stream: &mut TcpStream, device: u32, id: u32, data: &[u8]) -> Result<(), String> {
    let mut hdr = Vec::with_capacity(16 + data.len());
    hdr.extend_from_slice(MAGIC);
    hdr.extend_from_slice(&device.to_le_bytes());
    hdr.extend_from_slice(&id.to_le_bytes());
    hdr.extend_from_slice(&(data.len() as u32).to_le_bytes());
    hdr.extend_from_slice(data);
    stream.write_all(&hdr).map_err(|e| e.to_string())
}

fn read_exact(stream: &mut TcpStream, buf: &mut [u8]) -> Result<(), String> {
    stream.read_exact(buf).map_err(|e| e.to_string())
}

fn recv_packet(stream: &mut TcpStream) -> Result<(u32, u32, Vec<u8>), String> {
    let mut hdr = [0u8; 16];
    read_exact(stream, &mut hdr)?;
    if &hdr[0..4] != MAGIC {
        return Err("Invalid OpenRGB magic".into());
    }
    let device = u32::from_le_bytes(hdr[4..8].try_into().unwrap());
    let id = u32::from_le_bytes(hdr[8..12].try_into().unwrap());
    let size = u32::from_le_bytes(hdr[12..16].try_into().unwrap()) as usize;
    let mut data = vec![0u8; size];
    if size > 0 {
        read_exact(stream, &mut data)?;
    }
    Ok((device, id, data))
}

fn skip_mode(c: &mut Cursor<'_>) -> Result<(), String> {
    c.skip_string()?; // name
    let _value = c.i32()?;
    let _flags = c.u32()?;
    let _speed_min = c.u32()?;
    let _speed_max = c.u32()?;
    let _colors_min = c.u32()?;
    let _colors_max = c.u32()?;
    let _speed = c.u32()?;
    let _direction = c.u32()?;
    let _color_mode = c.u32()?;
    c.skip_colors()?;
    Ok(())
}

fn skip_zone(c: &mut Cursor<'_>) -> Result<(), String> {
    c.skip_string()?;
    let _zone_type = c.i32()?;
    let _min = c.u32()?;
    let _max = c.u32()?;
    let _count = c.u32()?;
    let matrix_len = c.u16()? as usize;
    if matrix_len > 0 {
        let _ = c.take(matrix_len)?;
    }
    Ok(())
}

fn skip_led(c: &mut Cursor<'_>) -> Result<(), String> {
    c.skip_string()?;
    let _value = c.u32()?;
    Ok(())
}

fn parse_num_colors(payload: &[u8]) -> Result<u16, String> {
    let mut c = Cursor::new(payload);
    let _data_size = c.u32()?;
    let _ty = c.i32()?;
    c.skip_string()?; // name
    c.skip_string()?; // vendor (protocol 1)
    c.skip_string()?; // description
    c.skip_string()?; // version
    c.skip_string()?; // serial
    c.skip_string()?; // location
    let num_modes = c.u16()?;
    let _active = c.i32()?;
    for _ in 0..num_modes {
        skip_mode(&mut c)?;
    }
    let num_zones = c.u16()?;
    for _ in 0..num_zones {
        skip_zone(&mut c)?;
    }
    let num_leds = c.u16()?;
    for _ in 0..num_leds {
        skip_led(&mut c)?;
    }
    c.u16()
}

fn connect(host: &str) -> Result<TcpStream, String> {
    let stream = TcpStream::connect(host).map_err(|e| {
        format!("OpenRGB not reachable at {host}: {e}. Start OpenRGB and enable SDK Server.")
    })?;
    stream
        .set_read_timeout(Some(Duration::from_secs(3)))
        .map_err(|e| e.to_string())?;
    stream
        .set_write_timeout(Some(Duration::from_secs(3)))
        .map_err(|e| e.to_string())?;
    Ok(stream)
}

fn negotiate(stream: &mut TcpStream) -> Result<u32, String> {
    // Advertise protocol 1 for simpler device parsing
    send_packet(stream, 0, ID_REQUEST_PROTOCOL_VERSION, &1u32.to_le_bytes())?;
    stream.set_read_timeout(Some(Duration::from_millis(800))).ok();
    let version = match recv_packet(stream) {
        Ok((_, _, data)) if data.len() >= 4 => {
            u32::from_le_bytes(data[0..4].try_into().unwrap()).min(1)
        }
        _ => 0,
    };
    stream.set_read_timeout(Some(Duration::from_secs(3))).ok();
    Ok(version)
}

pub fn probe(host: &str) -> OpenRgbStatus {
    match apply_color(host, 40, 180, 120) {
        Ok(devices) => OpenRgbStatus {
            ok: true,
            message: format!("OpenRGB ready — {devices} device(s)"),
            devices,
        },
        Err(e) => OpenRgbStatus {
            ok: false,
            message: e,
            devices: 0,
        },
    }
}

pub fn apply_color(host: &str, r: u8, g: u8, b: u8) -> Result<u32, String> {
    let mut stream = connect(host)?;
    let protocol = negotiate(&mut stream)?;

    let mut name = b"Desktop Hub\0".to_vec();
    send_packet(&mut stream, 0, ID_SET_CLIENT_NAME, &name)?;
    name.clear();

    send_packet(&mut stream, 0, ID_REQUEST_CONTROLLER_COUNT, &[])?;
    let (_, _, count_data) = recv_packet(&mut stream)?;
    if count_data.len() < 4 {
        return Err("Bad controller count from OpenRGB".into());
    }
    let count = u32::from_le_bytes(count_data[0..4].try_into().unwrap());

    let rgb = u32::from(r) | (u32::from(g) << 8) | (u32::from(b) << 16);

    for idx in 0..count {
        // Request controller data (protocol 1 payload = version)
        let req = if protocol >= 1 {
            1u32.to_le_bytes().to_vec()
        } else {
            Vec::new()
        };
        send_packet(&mut stream, idx, ID_REQUEST_CONTROLLER_DATA, &req)?;
        let (_, _, data) = recv_packet(&mut stream)?;
        let num_colors = match parse_num_colors(&data) {
            Ok(n) if n > 0 => n,
            _ => continue,
        };

        send_packet(&mut stream, idx, ID_SETCUSTOMMODE, &[])?;

        let mut payload = Vec::with_capacity(6 + num_colors as usize * 4);
        // data_size includes itself (4) + num_colors (2) + colors
        let data_size = 4u32 + 2 + num_colors as u32 * 4;
        payload.extend_from_slice(&data_size.to_le_bytes());
        payload.extend_from_slice(&num_colors.to_le_bytes());
        for _ in 0..num_colors {
            payload.extend_from_slice(&rgb.to_le_bytes());
        }
        send_packet(&mut stream, idx, ID_UPDATELEDS, &payload)?;
    }

    Ok(count)
}
