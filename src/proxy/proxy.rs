use std::fs::File;
use std::net::{IpAddr, SocketAddr};
use std::sync::Arc;
use std::time::Duration;
use std::{collections::VecDeque, env};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
    sync::Mutex,
    time::timeout,
};
#[path = "../structs.rs"]
pub mod structs;
use structs::ProxyState;

use crate::structs::{App, AppInputs, LogManager, ModBusLog, ModbusTcp};
use crate::tui::run_tui;

#[path = "../tui.rs"]
mod tui;

mod log;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = env::args().collect();

    let (timeout, s_addr, port, is_meta_addr, is_file_log) = get_args(args);

    let listener = if is_meta_addr {
        TcpListener::bind(format!("0.0.0.0:{}", port)).await?
    } else {
        TcpListener::bind(format!("127.0.0.1:{}", port)).await?
    };
    let write_to_host_stream = TcpStream::connect(s_addr).await?;
    let host_addr = write_to_host_stream.peer_addr()?;

    let write_to_host_stream = Arc::new(Mutex::new(write_to_host_stream));

    let proxy_state_main = Arc::new(Mutex::new(ProxyState::init()));

    let (tx, rx) = tokio::sync::mpsc::channel::<ModBusLog>(100);

    let log_manager = LogManager {
        logs: VecDeque::new(),
        rx,
    };

    let tui_state_clone = Arc::clone(&proxy_state_main);

    let autoscroll = false;
    let input_select = false;

    let app = App {
        log_m: log_manager,
        filtered_funcs_vec: Vec::new(),
        inputs: AppInputs::default(),
        autoscroll,
        filtered_ip_vec: Vec::new(),
        input_select,
        logs_total: 0,
    };

    tokio::spawn(async move {
        let _ = run_tui(tui_state_clone, app).await;
    });

    let log_file = if is_file_log {
        log::open_log_file("logs")?
    } else if cfg!(windows) {
        log::open_log_file("NUL")?
    } else {
        log::open_log_file("/dev/null")?
    };

    loop {
        let (mut stream, client_addr) = listener.accept().await?;
        let host_clone = Arc::clone(&write_to_host_stream);
        let mut log_file = File::try_clone(&log_file)?;
        let proxy_state = Arc::clone(&proxy_state_main);

        let tx = tx.clone();
        tokio::spawn(async move {
            loop {
                let buff = match handle(&mut stream, timeout).await {
                    Ok(x) => x,
                    Err(_) => {
                        if is_file_log {
                            log::write_bad_log_client(client_addr, &mut log_file);
                        }
                        return; // timeout expired or got incorrect data from client
                    }
                };

                let is_normal = check_request(&buff, &proxy_state, client_addr.ip()).await;

                if !is_normal {
                    if is_file_log {
                        log::write_bad_log_client(client_addr, &mut log_file);
                    }
                    _ = stream.shutdown().await;

                    return;

                // IF REQUEST NORMAL
                } else {
                    let log = ModBusLog {
                        header: parse_header(&buff),
                        peer: client_addr,
                        func_code: buff[7],
                    };
                    if is_file_log {
                        log::write_log(&log, &mut log_file);
                    }
                    let _ = tx.send(log).await; // SEND HEADER LOG TO TUI 

                    let mut guard = host_clone.lock().await;

                    let _ = guard.write_all(&buff).await;

                    let buff_resp = match handle(&mut guard, timeout).await {
                        Ok(x) => x,
                        Err(_) => {
                            if is_file_log {
                                log::write_bad_log_client_server(host_addr, &mut log_file);
                            }
                            return; // timeout expired or got incorrect data from the server
                        }
                    };
                    let is_normal = check_response(&buff_resp);
                    if !is_normal {
                        if is_file_log {
                            log::write_bad_log_client_server(host_addr, &mut log_file);
                        }
                        return;
                    }
                    let _ = stream.write_all(&buff_resp).await;
                }
            }
        });
    }
}

fn get_args(args: Vec<String>) -> (u64, SocketAddr, u16, bool, bool) {
    let mut timeout = 3;
    let mut s_addr = "127.0.0.1:8081".parse::<SocketAddr>().unwrap();
    let mut port = 8080;
    let mut is_meta = false;
    let mut iter = args.into_iter();
    let mut is_file_log = false;
    while let Some(arg) = iter.next() {
        match arg.as_str() {
            "-t" | "--timeout" => {
                if let Some(val) = iter.next() {
                    timeout = val.parse().unwrap_or(3);
                };
            }
            "-s" | "--server" => {
                // BACKEND SERVER's PORT
                if let Some(val) = iter.next()
                    && let Ok(addr) = val.trim().parse::<SocketAddr>()
                {
                    s_addr = addr;
                };
            }

            "-p" | "--port" => {
                if let Some(val) = iter.next() {
                    port = val.parse().unwrap_or(8080);
                };
            }
            "-m" | "--meta" => is_meta = true,

            "-l" | "--log" => is_file_log = true,
            _ => (),
        }
    }

    (timeout, s_addr, port, is_meta, is_file_log)
}

async fn handle(stream: &mut TcpStream, read_timeout: u64) -> Result<Vec<u8>, std::io::Error> {
    let mut header = [0; 7];
    let _ = stream.read_exact(&mut header).await?;

    let body_len = u16::from_be_bytes([header[4], header[5]]) as usize - 1; //-1 cuz of unit id 

    if body_len > 260 || body_len == 0 {
        return Err(std::io::Error::other("incorrect len"));
    }

    let mut body = vec![0u8; body_len];

    timeout(
        Duration::from_secs(read_timeout),
        stream.read_exact(&mut body),
    )
    .await??;

    let mut packet = header.to_vec();
    packet.extend_from_slice(&body[..body_len]);

    Ok(packet)
}

async fn check_request(buff: &[u8], proxy_state: &Arc<Mutex<ProxyState>>, peer: IpAddr) -> bool {
    if buff.len() < 7 {
        return false;
    }

    let length: u16 = u16::from_be_bytes([buff[4], buff[5]]);
    let guard = proxy_state.lock().await;

    // CHECK FUNC FILTERS
    if guard.is_func_filter && guard.filtered_funcs[buff[7] as usize] {
        return false;
    }
    // CHECK IP FILTERS
    if guard.is_ip_filter && guard.filtered_ip_hashset.contains(&peer) {
        return false;
    }
    if (length as usize) != (buff.len() - 6) || (buff[2] != 0 || buff[3] != 0) || buff.len() > 260 {
        return false;
    }

    true
}

fn check_response(buff: &[u8]) -> bool {
    if buff.len() < 7 {
        return false;
    }

    let length: u16 = u16::from_be_bytes([buff[4], buff[5]]);

    if (length as usize) != (buff.len() - 6) || (buff[2] != 0 || buff[3] != 0) || buff.len() > 260 {
        return false;
    }

    true
}

fn parse_header(buff: &[u8]) -> ModbusTcp {
    let transaction_id: u16 = u16::from_be_bytes([buff[0], buff[1]]);

    let protocol_id: u16 = u16::from_be_bytes([buff[2], buff[3]]);

    let length: u16 = u16::from_be_bytes([buff[4], buff[5]]);

    let unit_id: u8 = buff[6];

    ModbusTcp {
        transaction_id,
        protocol_id,
        length,
        unit_id,
    }
}
