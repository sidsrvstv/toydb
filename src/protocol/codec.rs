use bytes::{Buf, BufMut, BytesMut};
use std::io;

use crate::protocol::messages::*;
use crate::types::DataType;

const PROTOCOL_VERSION_3: i32 = 196608; // 3 << 16
const SSL_REQUEST_CODE: i32 = 80877103;

pub fn decode_startup(buf: &mut BytesMut) -> io::Result<Option<FrontendMessage>> {
    if buf.len() < 4 {
        return Ok(None);
    }

    let len = i32::from_be_bytes([buf[0], buf[1], buf[2], buf[3]]) as usize;
    if buf.len() < len {
        return Ok(None);
    }

    let mut msg_buf = buf.split_to(len);
    msg_buf.advance(4); // skip length

    if msg_buf.remaining() < 4 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Startup message too short",
        ));
    }

    let code = msg_buf.get_i32();

    if code == SSL_REQUEST_CODE {
        return Ok(Some(FrontendMessage::SslRequest));
    }

    if code != PROTOCOL_VERSION_3 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("Unsupported protocol version: {}", code),
        ));
    }

    let mut params = Vec::new();
    while msg_buf.remaining() > 1 {
        let key = read_cstring(&mut msg_buf)?;
        if key.is_empty() {
            break;
        }
        let value = read_cstring(&mut msg_buf)?;
        params.push((key, value));
    }

    Ok(Some(FrontendMessage::Startup { params }))
}

pub fn decode_message(buf: &mut BytesMut) -> io::Result<Option<FrontendMessage>> {
    if buf.len() < 5 {
        return Ok(None);
    }

    let msg_type = buf[0];
    let len = i32::from_be_bytes([buf[1], buf[2], buf[3], buf[4]]) as usize;

    if buf.len() < 1 + len {
        return Ok(None);
    }

    buf.advance(1); // type byte
    let mut msg_buf = buf.split_to(len);
    msg_buf.advance(4); // length field

    match msg_type {
        b'Q' => {
            let query = read_cstring(&mut msg_buf)?;
            Ok(Some(FrontendMessage::Query(query)))
        }
        b'X' => Ok(Some(FrontendMessage::Terminate)),
        _ => Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("Unknown message type: {}", msg_type as char),
        )),
    }
}

pub fn encode_message(msg: &BackendMessage, buf: &mut BytesMut) {
    match msg {
        BackendMessage::AuthenticationOk => {
            buf.put_u8(b'R');
            buf.put_i32(8); // length: 4 (self) + 4 (auth type)
            buf.put_i32(0); // auth ok
        }
        BackendMessage::ParameterStatus { name, value } => {
            let len = 4 + name.len() + 1 + value.len() + 1;
            buf.put_u8(b'S');
            buf.put_i32(len as i32);
            put_cstring(buf, name);
            put_cstring(buf, value);
        }
        BackendMessage::BackendKeyData { process_id, secret_key } => {
            buf.put_u8(b'K');
            buf.put_i32(12); // length: 4 + 4 + 4
            buf.put_i32(*process_id);
            buf.put_i32(*secret_key);
        }
        BackendMessage::ReadyForQuery(status) => {
            buf.put_u8(b'Z');
            buf.put_i32(5); // length: 4 + 1
            buf.put_u8(status.as_byte());
        }
        BackendMessage::RowDescription(fields) => {
            let mut body = BytesMut::new();
            body.put_i16(fields.len() as i16);
            for field in fields {
                put_cstring(&mut body, &field.name);
                body.put_i32(0); // table OID
                body.put_i16(0); // column attr number
                body.put_i32(type_oid(&field.data_type)); // type OID
                body.put_i16(type_size(&field.data_type)); // type size
                body.put_i32(-1); // type modifier
                body.put_i16(0); // format code (0 = text)
            }
            buf.put_u8(b'T');
            buf.put_i32(4 + body.len() as i32);
            buf.extend_from_slice(&body);
        }
        BackendMessage::DataRow(values) => {
            let mut body = BytesMut::new();
            body.put_i16(values.len() as i16);
            for val in values {
                match val {
                    Some(s) => {
                        let bytes = s.as_bytes();
                        body.put_i32(bytes.len() as i32);
                        body.extend_from_slice(bytes);
                    }
                    None => {
                        body.put_i32(-1); // NULL
                    }
                }
            }
            buf.put_u8(b'D');
            buf.put_i32(4 + body.len() as i32);
            buf.extend_from_slice(&body);
        }
        BackendMessage::CommandComplete(tag) => {
            let len = 4 + tag.len() + 1;
            buf.put_u8(b'C');
            buf.put_i32(len as i32);
            put_cstring(buf, tag);
        }
        BackendMessage::ErrorResponse { severity, message, code } => {
            let mut body = BytesMut::new();
            body.put_u8(b'S'); // severity field
            put_cstring(&mut body, severity);
            body.put_u8(b'C'); // code field
            put_cstring(&mut body, code);
            body.put_u8(b'M'); // message field
            put_cstring(&mut body, message);
            body.put_u8(0); // terminator

            buf.put_u8(b'E');
            buf.put_i32(4 + body.len() as i32);
            buf.extend_from_slice(&body);
        }
        BackendMessage::EmptyQueryResponse => {
            buf.put_u8(b'I');
            buf.put_i32(4);
        }
    }
}

pub fn encode_ssl_reject(buf: &mut BytesMut) {
    buf.put_u8(b'N');
}

fn read_cstring(buf: &mut BytesMut) -> io::Result<String> {
    if let Some(pos) = buf.iter().position(|&b| b == 0) {
        let bytes = buf.split_to(pos);
        buf.advance(1); // skip null terminator
        String::from_utf8(bytes.to_vec()).map_err(|e| {
            io::Error::new(io::ErrorKind::InvalidData, format!("Invalid UTF-8: {}", e))
        })
    } else {
        Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Missing null terminator in string",
        ))
    }
}

fn put_cstring(buf: &mut BytesMut, s: &str) {
    buf.extend_from_slice(s.as_bytes());
    buf.put_u8(0);
}

fn type_oid(dt: &DataType) -> i32 {
    match dt {
        DataType::Integer => 23,  // INT4OID
        DataType::Text => 25,     // TEXTOID
        DataType::Boolean => 16,  // BOOLOID
    }
}

fn type_size(dt: &DataType) -> i16 {
    match dt {
        DataType::Integer => 4,
        DataType::Text => -1,   // variable length
        DataType::Boolean => 1,
    }
}
