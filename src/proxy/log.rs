use crate::structs::ModBusLog;
use std::{
    fs::{File, OpenOptions},
    io::{self, Write},
    net::SocketAddr,
    path::Path,
};

pub fn open_log_file<P: AsRef<Path>>(path: P) -> io::Result<File> {
    OpenOptions::new()
        .read(true)
        .create(true)
        .append(true)
        .open(path)
}

pub fn write_log(log: &ModBusLog, file: &mut File) {
    let string_log = format!(
        "
    -----------------
    trans_id : {}
    protocol_id: {}
    length: {}
    unit_id: {}
    --------------
    peer: {} 
    func_code: {}

    -------------------------------------------\n
",
        log.header.transaction_id,
        log.header.protocol_id,
        log.header.length,
        log.header.unit_id,
        log.peer,
        log.func_code
    );

    let _ = file.write_all(string_log.as_bytes());
}

pub fn write_bad_log_client(addr: SocketAddr, file: &mut File) {
    let _ = file.write_all(
        format!(
            "
-----------------------------------------------

BAD/FILTERED PACKET OR TIMEOUT FROM CLIENT {}

----------------------------------------------\n
",
            addr
        )
        .as_bytes(),
    );
}

pub fn write_bad_log_client_server(addr: SocketAddr, file: &mut File) {
    let _ = file.write_all(
        format!(
            "
-----------------------------------------------

BAD PACKET PACKET OR TIMEOUT FROM SERVER {}

----------------------------------------------\n
",
            addr
        )
        .as_bytes(),
    );
}
